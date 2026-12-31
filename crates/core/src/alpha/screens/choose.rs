//! Choosing the characters, their styles and the speed (`0x1DF68`), over the backdrop that other screens also have.

use super::{
    Contender,
    backdrop::put_choosing_colors,
    body::Body,
    piece::{BEHIND, COMMON, FRONT, ONE, PORTRAITS, Path, Piece, Trip, put_colors},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, Style, byte, word},
        fight::Random,
        scene::Paint,
        sound::{at_column, orders},
        sprite::{ADDED_PART, ADDED_TILES, Block, Sprite},
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::vec::Vec;

/// The buttons, the directions, and the start button, as the hardware has them.
const BUTTONS: u16 = 0x7700;
const PUNCHES: u16 = 0x700;
const START: u16 = 0x8000;
const RIGHT: u16 = 1;
const LEFT: u16 = 2;
const DOWN: u16 = 4;
const UP: u16 = 8;

/// The lists with the names and the bands, with the texts and the cursors, and with the portraits.
const NAMES: u32 = 0x8_7352;
const TEXTS: u32 = 0x2F_31B0;
const LISTS: u32 = 0x30_1FA2;

/// What is chosen, one thing after the other. Each one is a bit in what a player has already done.
const CHARACTER: u8 = 0;
const STYLE: u8 = 1;
const SPEED: u8 = 2;
const EVERYTHING: u8 = 3;
const OVER: u8 = 4;

/// The way of playing, as the game has it.
fn style_of(number: i8) -> Style {
    match number {
        0 => Style::A,
        1.. => Style::V,
        _ => Style::X,
    }
}

/// What is known of who a player has now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Look {
    who: u8,
    style: i8,
    has_kick_colors: bool,
}

fn is_new(chooser: &Option<Chooser>) -> bool {
    chooser.is_some_and(|one| one.is_new)
}

/// The board turns to the side of the only one: of those who choose when it comes, and of those who play when it goes.
fn turns(players: [bool; 2]) -> i16 {
    match players {
        [true, false] => -1,
        [false, true] => 1,
        _ => 0,
    }
}

fn signed(style: Style) -> i8 {
    match style {
        Style::A => 0,
        Style::V => 1,
        Style::X => -1,
    }
}

impl Look {
    fn contender(self) -> Contender {
        Contender {
            character: Character { index: self.who, style: style_of(self.style), is_bare: false },
            has_kick_colors: self.has_kick_colors,
            hides_style: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Starts,
    Chooses,
    /// It has been chosen, and it stays for a while.
    Waits,
}

/// One of the players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Chooser {
    phase: u8,
    stage: Stage,
    left: u16,
    at: [u8; 2],
    look: Look,
    /// The place of somebody at random where the cursor is, if it is in one of them (`$3F`), and the last one where it was.
    random: u8,
    last_random: u8,
    /// How long the cursor has been in the middle, and whether it has been there for enough time to find who is hidden.
    held: u8,
    finds: bool,
    has_found: bool,
    /// What has been chosen, and what has been so for a while (`$3C` and `$15B`).
    chosen: u8,
    done: u8,
    /// The last one that was chosen, and the style.
    before: (u8, i8),
    /// They choose now, and were not playing before.
    is_new: bool,
    /// They always have style X.
    is_x: bool,
    /// They chose the character with a punch.
    is_punch: bool,
}

/// Places of the board in each row and column, and the last place in each table.
const SIDE: u8 = 8;

impl Chooser {
    fn new(enters: Enters) -> Self {
        let mut new = Self::at(match enters {
            Enters::Chooses(who) => who,
            Enters::Has(contender) => contender.character.index,
        });
        if let Enters::Has(Contender { character, has_kick_colors, .. }) = enters {
            const BOTH: u8 = 1 << CHARACTER | 1 << STYLE;
            (new.look.style, new.look.has_kick_colors) = (signed(character.style), has_kick_colors);
            new.before.1 = new.look.style;
            (new.chosen, new.done, new.is_new) = (BOTH, BOTH, false);
        }
        new
    }

    fn at(who: u8) -> Self {
        Self {
            phase: CHARACTER,
            stage: Stage::Starts,
            left: 0,
            at: [0; 2],
            look: Look { who, style: 0, has_kick_colors: false },
            random: 0,
            last_random: 0,
            held: 0,
            finds: false,
            has_found: false,
            chosen: 0,
            done: 0,
            before: (who, 0),
            is_new: true,
            is_x: false,
            is_punch: false,
        }
    }

    fn has_chosen(&self, phase: u8) -> bool {
        self.chosen >> phase & 1 != 0
    }

    fn has_done(&self, phase: u8) -> bool {
        self.done >> phase & 1 != 0
    }

    /// Somebody at random is seen now.
    fn is_rolling(&self) -> bool {
        self.random != 0 && self.last_random == 0
    }

    /// Goes to what comes after (`$4`).
    fn follow(&mut self) {
        self.phase += 1;
        self.stage = Stage::Starts;
    }

    fn count(&mut self) -> bool {
        self.left = self.left.wrapping_sub(1);
        self.left == 0
    }

    /// Somebody at random (`0x1E898`).
    fn roll(
        &mut self,
        program: &Memory,
        random: &mut Random,
        has_all: bool,
    ) -> Result<(), DataError> {
        const ANYBODY: u32 = Memory::encrypted(0x1_E8C4);
        const WITH_ALL: u32 = 0x40;
        if self.last_random == 0 {
            let at = u32::from(random.roll() & 0x3F) + if has_all { WITH_ALL } else { 0 };
            self.look.who = byte(program, ANYBODY + at)?;
        }
        Ok(())
    }

    /// The character (`0x1E596`).
    fn choose(
        &mut self,
        screen: &mut Shared<'_>,
        [now, before]: [u16; 2],
    ) -> Result<(), DataError> {
        const TIME: u16 = 0x4B0;
        let program = screen.program;
        let pressed = now & !before;
        match self.stage {
            Stage::Starts => {
                const PLACES: u32 = Memory::encrypted(0x1_E60A);
                (self.held, self.finds, self.has_found, self.random) = (0, false, false, 0);
                let mut place = self.look.who;
                if self.last_random != 0 {
                    place = self.last_random & RANDOM;
                    self.random = place;
                }
                let at = PLACES + 2 * u32::from(place);
                self.at = [byte(program, at)?, byte(program, at + 1)?];
                if self.has_done(CHARACTER) {
                    self.follow();
                    return self.choose_style(screen, [now, before]);
                }
                self.stage = Stage::Chooses;
                self.left = TIME;
                self.last_random = self.random;
            }
            Stage::Chooses => {
                if self.count() {
                    return self.take(screen, now, true);
                }
                if screen.has_all {
                    const MIDDLE: [u8; 2] = [3; 2];
                    const HELD: u8 = 0x3C;
                    self.held = if self.at == MIDDLE { self.held.saturating_add(1) } else { 0 };
                    self.finds |= self.held >= HELD;
                }
                if pressed & BUTTONS != 0 {
                    return self.take(screen, now, pressed & PUNCHES != 0);
                }
                if pressed & (UP | DOWN | LEFT | RIGHT) != 0 {
                    return self.go(screen, pressed);
                }
                if self.random != 0 {
                    self.roll(program, screen.random, screen.has_all)?;
                }
            }
            Stage::Waits => {
                if self.count() {
                    const FOUND: u8 = 0x80;
                    self.follow();
                    self.done |= 1 << CHARACTER;
                    let found = if self.has_found { FOUND } else { 0 };
                    self.last_random = if self.random == 0 { 0 } else { self.random | found };
                    if self.has_chosen(STYLE) {
                        self.done |= 1 << STYLE;
                    }
                }
            }
        }
        Ok(())
    }

    /// Moves the cursor (`0x1E696`).
    fn go(&mut self, screen: &mut Shared<'_>, pressed: u16) -> Result<(), DataError> {
        const BOARD: u32 = Memory::encrypted(0x1_E724);
        /// The cursor goes past these ones.
        const HOLE: u8 = 0x3F;
        /// Those where a player cannot be, with the bit of each one, and those where there is somebody at random.
        const FORBIDDEN: u8 = 0x40;
        const ANYBODY: u8 = 0x20;
        let is = |way| u8::from(pressed & way != 0);
        let [mut x, mut y] = self.at;
        let place = loop {
            y = y.wrapping_sub(is(UP)).wrapping_add(is(DOWN)) % SIDE;
            x = x.wrapping_sub(is(LEFT)).wrapping_add(is(RIGHT)) % SIDE;
            let place = byte(screen.program, BOARD + u32::from(SIDE * y + x))?;
            if place != HOLE {
                break place;
            }
        };
        if place & FORBIDDEN << screen.side != 0 {
            return Ok(());
        }
        (self.random, self.last_random, self.has_found) = (0, 0, false);
        if place & ANYBODY != 0 {
            self.random = place & RANDOM;
            self.roll(screen.program, screen.random, screen.has_all)?;
        } else {
            self.look.who = place;
        }
        self.at = [x, y];
        let is_same = self.look.who == self.before.0 && self.random == 0;
        self.look.style = if is_same { self.before.1 } else { 0 };
        Ok(())
    }

    /// Those that are hidden, for who has found them (`0x1E97C`).
    fn find(&mut self, now: u16) {
        const BALROG: u8 = 0x15;
        const JUNI: u8 = 0x1E;
        const JULI: u8 = 0x1F;
        /// The direction of both, in each place of somebody at random.
        const WAYS: [[u16; 2]; 4] = [[UP, LEFT], [DOWN, RIGHT], [UP, RIGHT], [DOWN, LEFT]];
        let [first, second] = WAYS[usize::from(self.random & 3)];
        let found = [(START, BALROG), (first, JUNI), (second, JULI)];
        let is_there = self.finds && self.random != 0 && self.last_random == 0;
        let who = found.iter().find(|(way, _)| is_there && now & way != 0);
        self.finds = who.is_some();
        if let Some((_, who)) = who {
            self.look.who = *who;
            self.has_found = true;
        }
    }

    /// The character is this one (`0x1E764`).
    fn take(&mut self, screen: &mut Shared<'_>, now: u16, is_punch: bool) -> Result<(), DataError> {
        self.wait();
        self.chosen |= 1 << CHARACTER;
        self.find(now);
        self.before.0 = self.look.who;
        self.is_punch = is_punch;
        if let Some(style) = screen.friend_style() {
            self.look.style = style;
            self.take_colors(screen, is_punch);
            return Ok(());
        }
        if self.is_x {
            self.look.style = signed(Style::X);
            self.take_colors(screen, is_punch);
            return Ok(());
        }
        // Somebody at random also has a style at random.
        if self.random != 0 && !self.finds && !self.has_found {
            const STYLES: u32 = Memory::encrypted(0x1_E842);
            if self.last_random == 0 {
                let at = u32::from(screen.clock & 0xF) + 0x10 * u32::from(self.random & 1);
                self.look.style = byte(screen.program, STYLES + at)? as i8;
            }
            self.take_colors(screen, is_punch);
        }
        Ok(())
    }

    fn wait(&mut self) {
        const SEEN: u16 = 0x20;
        self.stage = Stage::Waits;
        self.left = SEEN;
    }

    /// Those of the punches or those of the kicks, unless the other player has the same (`0x1E7F6`).
    fn take_colors(&mut self, screen: &Shared<'_>, is_punch: bool) {
        self.look.has_kick_colors = !is_punch;
        if screen.taken == Some(self.look) {
            self.look.has_kick_colors = is_punch;
        }
        self.chosen |= 1 << STYLE;
        self.before.1 = self.look.style;
    }

    /// The style (`0x1EA12`).
    fn choose_style(
        &mut self,
        screen: &mut Shared<'_>,
        [now, before]: [u16; 2],
    ) -> Result<(), DataError> {
        let pressed = now & !before;
        match self.stage {
            Stage::Starts => {
                if self.has_done(STYLE) {
                    self.follow();
                    self.choose_speed(screen, [now, before]);
                    return Ok(());
                }
                const VOICE: u16 = 0x11F;
                screen.says.push(orders::announcer(VOICE));
                self.stage = Stage::Chooses;
                self.left = MORE_TIME;
            }
            Stage::Chooses => {
                let is_late = self.count();
                let friend = screen.friend_style().filter(|_| !is_late);
                if is_late || friend.is_some() || pressed & BUTTONS != 0 {
                    self.wait();
                    self.look.style = friend.unwrap_or(self.look.style);
                    let is_punch = if friend.is_some() {
                        self.is_punch
                    } else {
                        is_late || pressed & PUNCHES != 0
                    };
                    self.take_colors(screen, is_punch);
                    return Ok(());
                }
                let style = &mut self.look.style;
                if pressed & UP != 0 {
                    *style = if *style < 0 { 1 } else { *style - 1 };
                }
                if pressed & DOWN != 0 {
                    *style = if *style > 0 { -1 } else { *style + 1 };
                }
            }
            Stage::Waits => {
                if self.count() {
                    self.follow();
                    self.done |= 1 << STYLE;
                }
            }
        }
        Ok(())
    }

    /// The speed, which only the first one chooses (`0x1EB2C`).
    fn choose_speed(&mut self, screen: &mut Shared<'_>, [now, before]: [u16; 2]) {
        const LAST: u8 = 1;
        let pressed = now & !before;
        match self.stage {
            Stage::Starts if self.has_done(SPEED) || *screen.is_speed_taken => {
                self.phase = OVER;
                self.done |= 1 << SPEED;
            }
            Stage::Starts => {
                *screen.is_speed_taken = true;
                *screen.speed = LAST;
                self.stage = Stage::Chooses;
                self.left = MORE_TIME;
            }
            Stage::Chooses => {
                if self.count() || pressed & BUTTONS != 0 {
                    self.wait();
                    self.chosen |= 1 << SPEED;
                } else if (pressed & UP != 0) != (pressed & DOWN != 0) {
                    *screen.speed ^= LAST;
                }
            }
            Stage::Waits => {
                if self.count() {
                    self.follow();
                    self.done |= 1 << SPEED;
                }
            }
        }
    }
}

/// Of the places of somebody at random, what says which one it is.
const RANDOM: u8 = 0x23;
/// How long there is for the style and for the speed.
const MORE_TIME: u16 = 0x258;

/// What a player can see and change.
struct Shared<'a> {
    program: &'a Memory,
    random: &'a mut Random,
    says: &'a mut Vec<Order>,
    side: usize,
    /// The other one, if they have already chosen.
    taken: Option<Look>,
    are_friends: bool,
    has_all: bool,
    clock: u8,
    speed: &'a mut u8,
    is_speed_taken: &'a mut bool,
}

impl Shared<'_> {
    /// The one that the other one has already chosen, if they have to have the same (`0x1E796` and `0x1EA5E`).
    fn friend_style(&self) -> Option<i8> {
        self.taken.filter(|_| self.are_friends).map(|one| one.style)
    }
}

/// What is drawn. All but the first three have three phases, like what is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The board comes round and round: the faces, and what is behind each one.
    Board { is_behind: bool, turn: Turn },
    /// The place of each player, and what is behind it.
    Cursor { is_behind: bool, count: u16 },
    /// A band goes on and on. It may come from the middle, where it is while somebody is asked whether they go on.
    Band { back: Option<Closes> },
    /// The name of who they have, and then what is chosen.
    Label,
    /// The two parts of the name, and then strips, and then the two speeds.
    Name { index: u8 },
    /// The character, and then the names of the styles.
    Body,
    /// The portrait, and then what the style is.
    Portrait,
}

/// How high a band that comes from the middle is, of 4096 parts and less than usual, and how fast it closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Closes {
    size: i16,
    speed: i16,
}

impl Default for Closes {
    fn default() -> Self {
        Self { size: 0, speed: -0x200 }
    }
}

impl Closes {
    fn step(&mut self) {
        const CLOSED: i16 = -0x1000;
        const MORE: i16 = 0x22;
        if self.size > CLOSED {
            self.size = (self.size + self.speed).max(CLOSED);
            self.speed += MORE;
        }
    }
}

/// How the board is seen: its size and its angle, and how both change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Turn {
    /// Of 256 parts, from its usual size.
    size: i16,
    grows: i16,
    more: i16,
    angle: u16,
    spins: i16,
    more_spin: i16,
    /// The faces where the players are have something else behind.
    shows_players: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Starts,
    /// The name is another one, and it comes again.
    Again,
    Comes,
    Stays,
    /// What is seen while nothing else is asked.
    Slows,
    Leaves,
    Gone,
}

/// Something that goes with another thing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Mark {
    /// Which one it is, or zero.
    number: u16,
    animation: Animation,
    /// Steps that it still trembles, and how far it is now.
    trembles: u8,
    shake: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Thing {
    kind: Kind,
    side: usize,
    phase: u8,
    state: State,
    piece: Piece,
    trip: Trip,
    /// Where it leaves to.
    from: i16,
    is_seen: bool,
    /// It has already been seen, in this phase or in another one.
    was_seen: bool,
    /// It is a bit nearer the middle.
    is_nudged: bool,
    /// How far something that goes on and on is, and how fast it goes.
    round: i32,
    speed: i32,
    /// What it has now.
    look: Option<Look>,
    body: Option<Body>,
    /// Steps of a color, and which one it is.
    colors: [u8; 2],
    marks: [Mark; 2],
}

/// What the things change of the screen, or see of it.
struct View<'a> {
    program: &'a Memory,
    choosers: &'a [Option<Chooser>; 2],
    says: &'a mut Vec<Order>,
    speed: u8,
    clock: u8,
    is_leaving: bool,
    come: &'a mut u8,
    paints: &'a mut [Paints; 2],
}

/// The colors of a player that have already changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Paints {
    body: Option<Look>,
    portrait: Option<Look>,
    /// Where those of what is chosen now are.
    cursor: Option<u32>,
}

/// How each player enters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enters {
    /// They choose, and start at this character.
    Chooses(u8),
    /// They have already chosen, and only choose the speed.
    Has(Contender),
}

/// The screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choose {
    choosers: [Option<Chooser>; 2],
    speed: u8,
    is_speed_taken: bool,
    /// They will fight together.
    are_friends: bool,
    has_all: bool,
    /// Its background.
    look: u8,
    /// Steps that it still waits, after the first one.
    waits: u8,
    clock: u8,
    things: Vec<Thing>,
    /// Which parts of the board have come (`$17`).
    come: u8,
    is_ready: bool,
    /// Steps until it ends, when everybody has chosen.
    left: Option<u8>,
    paints: [Paints; 2],
    says: Vec<Order>,
}

/// Which parts of the board there are.
const BOTH: u8 = 3;

/// Steps between the first one and the others when somebody comes in, with the first one.
const WAITS: u8 = 0x12;

impl Choose {
    /// With `clock`, that is any number, and with `has_all` those who are hidden can also be found. If somebody comes in
    /// while the other one plays, `is_back`.
    pub fn new(
        choosers: [Option<Enters>; 2],
        look: u8,
        clock: u8,
        has_all: bool,
        is_back: bool,
    ) -> Self {
        const MUSIC: u16 = 2;
        const SIZE: i16 = -0x1000;
        const GROWS: [i16; 2] = [0x1E1, -0x1E];
        const SPIN: [i16; 2] = [0x1E1E, -0x1E1];
        let choosers = choosers.map(|who| who.map(Chooser::new));
        let turns = turns(choosers.each_ref().map(is_new));
        let turn = Turn {
            size: SIZE,
            grows: GROWS[0],
            more: GROWS[1],
            angle: 0,
            spins: turns * SPIN[0],
            more_spin: turns * SPIN[1],
            shows_players: false,
        };
        let mut things = Vec::new();
        let mut both = |kind: &dyn Fn(usize) -> Kind| {
            things.extend([0, 1].map(|side| Thing::new(kind(side), side)));
        };
        both(&|_| Kind::Cursor { is_behind: false, count: 0 });
        both(&|side| Kind::Board { is_behind: side == 1, turn });
        both(&|_| Kind::Cursor { is_behind: true, count: 0 });
        both(&|side| Kind::Band {
            back: (is_back && is_new(&choosers[side])).then(Closes::default),
        });
        both(&|_| Kind::Label);
        both(&|_| Kind::Name { index: 0 });
        both(&|_| Kind::Name { index: 1 });
        both(&|_| Kind::Body);
        both(&|_| Kind::Portrait);
        Self {
            choosers,
            speed: 1,
            is_speed_taken: false,
            are_friends: false,
            look,
            has_all,
            clock,
            things,
            waits: if is_back { WAITS } else { 0 },
            come: 0,
            is_ready: false,
            left: None,
            paints: [Paints::default(); 2],
            says: alloc::vec![orders::STOP_MUSIC, orders::track(MUSIC)],
        }
    }

    /// Whether everybody has chosen, and it has already gone.
    pub fn is_over(&self) -> bool {
        self.left == Some(0)
    }

    /// Who each player has now.
    pub fn chosen(&self) -> [Option<Contender>; 2] {
        self.choosers.map(|one| one.map(|one| one.look.contender()))
    }

    /// Which one of the two speeds.
    pub fn speed(&self) -> u8 {
        self.speed
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step. `pads` has what each player presses now, and what they pressed in the step before.
    pub fn step(
        &mut self,
        program: &Memory,
        pads: [[u16; 2]; 2],
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.clock = self.clock.wrapping_add(1);
        // It is all put there, and then it waits.
        let is_first = self.waits == WAITS;
        self.waits = self.waits.saturating_sub(1);
        if self.waits > 0 && !is_first {
            return Ok(());
        }
        if let Some(left) = &mut self.left {
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.things.clear();
                return Ok(());
            }
        }
        if !self.is_ready && self.come == BOTH {
            const VOICE: u16 = 0x11E;
            self.is_ready = true;
            self.says.push(orders::announcer(VOICE));
        }
        if self.is_ready && self.left.is_none() {
            self.choose(program, pads, random)?;
        }
        let mut view = View {
            program,
            choosers: &self.choosers,
            says: &mut self.says,
            speed: self.speed,
            clock: self.clock,
            is_leaving: self.left.is_some(),
            come: &mut self.come,
            paints: &mut self.paints,
        };
        for thing in self.things.iter_mut().rev() {
            thing.step(&mut view)?;
        }
        for thing in self.things.iter_mut().rev() {
            thing.step_marks(&view)?;
        }
        Ok(())
    }

    /// Both will fight together, with the style of the first one who chooses it.
    pub fn share_style(&mut self) {
        self.are_friends = true;
    }

    /// This player cannot choose the style (`0x1E7B0`).
    pub fn keep_to_x(&mut self, side: usize) {
        if let Some(chooser) = &mut self.choosers[side] {
            chooser.is_x = true;
        }
    }

    fn choose(
        &mut self,
        program: &Memory,
        pads: [[u16; 2]; 2],
        random: &mut Random,
    ) -> Result<(), DataError> {
        const SEEN: u8 = 0x20;
        for (side, pads) in pads.into_iter().enumerate() {
            let taken = self.choosers[1 - side].filter(|one| one.has_chosen(STYLE));
            let Some(chooser) = &mut self.choosers[side] else { continue };
            let mut screen = Shared {
                program,
                random,
                says: &mut self.says,
                side,
                taken: taken.map(|one| one.look),
                are_friends: self.are_friends,
                has_all: self.has_all,
                clock: self.clock,
                speed: &mut self.speed,
                is_speed_taken: &mut self.is_speed_taken,
            };
            match chooser.phase {
                CHARACTER => chooser.choose(&mut screen, pads)?,
                STYLE => chooser.choose_style(&mut screen, pads)?,
                SPEED => chooser.choose_speed(&mut screen, pads),
                _ => chooser.phase = OVER,
            }
        }
        if self.choosers.iter().flatten().all(|one| one.phase == OVER) {
            self.left = Some(SEEN);
        }
        Ok(())
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        self.sides(program, 0)
    }

    /// The same with what each side has so many columns farther from the middle, and with the bands going on until there.
    pub fn sides(&self, program: &Memory, columns: i16) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for row in [BEHIND, FRONT] {
            for thing in self.things.iter().rev() {
                if thing.is_seen && thing.piece.row == row {
                    objects.extend(thing.list(program, &self.choosers, columns)?);
                }
            }
        }
        Ok(objects)
    }

    /// Puts all its colors.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        put_choosing_colors(program, colors, self.look)?;
        const BODIES: usize = 8;
        const CURSORS: usize = 0x14;
        for (side, paints) in self.paints.iter().enumerate() {
            if let Some(look) = paints.body {
                let Contender { character, has_kick_colors, .. } = look.contender();
                let from = character.colors_at(program, has_kick_colors)?;
                put_colors(program, colors, BODIES + side, from, 1)?;
            }
            if let Some(look) = paints.portrait {
                look.contender().paint(program, colors, 4 * side)?;
            }
            if let Some(from) = paints.cursor {
                put_colors(program, colors, CURSORS + side, from, 1)?;
            }
        }
        Ok(())
    }
}

/// The columns and the rows of the board on the screen.
const COLUMNS: u32 = Memory::encrypted(0x8_5ED2);
const ROWS: u32 = Memory::encrypted(0x8_5EE2);
const MIDDLE: [i16; 2] = [0xC0, 0x80];

/// Tiles where a strip goes on.
const ROW: i16 = 0x10;
/// The names that go across, for the first player.
const LABELS: u32 = 0xA;
/// Sounds of the cursor.
const MOVES: u16 = 0xC0;
const CHOSEN: u16 = 0xC1;
/// Steps that a color is seen.
const NEXT_COLOR: u8 = 6;

/// Where the colors of what is chosen now are.
fn cursor_colors(style: i8, step: u8) -> u32 {
    const COLORS: u32 = 0x35_EFB4;
    const BYTES: i32 = 32;
    COLORS.wrapping_add_signed((4 * i32::from(style) + i32::from(step)) * BYTES)
}

/// How high the name of a style, and one of the speeds, are.
fn style_height(style: i8) -> i32 {
    const HEIGHTS: [i32; 3] = [0xC8, 0x80, 0x38];
    HEIGHTS[(style + 1) as usize] * ONE
}

fn speed_height(speed: u8) -> i32 {
    const HEIGHTS: [i32; 2] = [0x98, 0x68];
    HEIGHTS[usize::from(speed)] * ONE
}

/// Counts how far something that is so long is.
fn turn_round(round: &mut i32, speed: i32, size: i16) {
    *round = (*round + speed).rem_euclid(i32::from(size.max(1)) * ONE);
}

impl Thing {
    fn new(kind: Kind, side: usize) -> Self {
        let part = if matches!(kind, Kind::Cursor { .. }) { COMMON } else { PORTRAITS };
        let mut piece = Piece::new(Animation::default(), [0; 2], part);
        piece.row = BEHIND;
        Self {
            kind,
            side,
            phase: 0,
            state: State::Starts,
            piece,
            trip: Trip::default(),
            from: 0,
            is_seen: false,
            was_seen: false,
            is_nudged: false,
            round: 0,
            speed: 0,
            look: None,
            body: None,
            colors: [0; 2],
            marks: [Mark::default(), Mark::default()],
        }
    }

    /// The last part of what some pictures say of themselves: how long a strip is, or what goes with it.
    fn mark(&self) -> u16 {
        u16::from_be_bytes(self.piece.animation.mark)
    }

    fn step(&mut self, view: &mut View<'_>) -> Result<(), DataError> {
        match self.kind {
            Kind::Board { is_behind, turn } => self.step_board(is_behind, turn, view),
            Kind::Cursor { is_behind, count } => {
                const FASTER: u16 = 0x80;
                const AGAIN: u16 = 0xA00;
                let mut count = if self.state == State::Starts { 0 } else { count + FASTER };
                if count >= AGAIN {
                    count &= 0xFF;
                }
                self.kind = Kind::Cursor { is_behind, count };
                self.step_cursor(is_behind, view)
            }
            Kind::Band { back } => self.step_band(back, view),
            _ => self.step_phase(view),
        }
    }

    /// The board (`0x85B14`).
    fn step_board(
        &mut self,
        is_behind: bool,
        mut turn: Turn,
        view: &mut View<'_>,
    ) -> Result<(), DataError> {
        const GOES: [i16; 2] = [-0x300, 0xC0];
        const FAR: i16 = 0x4000;
        let go = |turn: &mut Turn| {
            turn.size = turn.size.wrapping_add(turn.grows);
            turn.grows = turn.grows.wrapping_add(turn.more);
            turn.angle = turn.angle.wrapping_add_signed(turn.spins);
            turn.spins = turn.spins.wrapping_add(turn.more_spin);
        };
        self.is_seen = true;
        match self.state {
            State::Starts => {
                self.piece =
                    Piece { row: BEHIND, ..Piece::new(self.piece.animation, MIDDLE, PORTRAITS) };
                if !is_behind {
                    self.piece.animation = Animation::of(view.program, NAMES, 0)?;
                }
                self.is_seen = false;
                self.state = State::Comes;
            }
            State::Comes => {
                go(&mut turn);
                if turn.size >= 0 {
                    (turn.size, turn.angle) = (0, 0);
                    self.state = State::Stays;
                    *view.come |= 1 << u8::from(is_behind);
                }
            }
            State::Stays => {
                turn.shows_players = true;
                if view.is_leaving {
                    self.state = State::Leaves;
                    let turns = turns(view.choosers.map(|one| one.is_some()));
                    [turn.grows, turn.more] = GOES;
                    [turn.spins, turn.more_spin] = GOES.map(|one| turns * one);
                }
            }
            State::Leaves => {
                go(&mut turn);
                if turn.size >= FAR {
                    self.state = State::Gone;
                }
            }
            _ => self.is_seen = false,
        }
        self.kind = Kind::Board { is_behind, turn };
        Ok(())
    }

    /// The place of a player (`0x85D72`).
    fn step_cursor(&mut self, is_behind: bool, view: &mut View<'_>) -> Result<(), DataError> {
        const TEXT: u32 = 2;
        self.is_seen = false;
        let Some(chooser) = view.choosers[self.side] else { return Ok(()) };
        let is_even = (view.clock as usize + self.side) & 1 == 0;
        let mut row = 0;
        match self.state {
            State::Starts => {
                self.piece.paint = Paint::Further(self.side as u8);
                self.state = State::Again;
                return Ok(());
            }
            State::Again => {
                if *view.come == BOTH {
                    self.state = State::Comes;
                }
                return Ok(());
            }
            State::Comes => {
                self.state = if chooser.has_done(CHARACTER) { State::Leaves } else { State::Stays };
                return self.go_to(&chooser, view);
            }
            State::Stays => {
                const SLOW: u8 = 3;
                if chooser.has_chosen(CHARACTER) {
                    self.state = State::Slows;
                    self.say(CHOSEN, is_behind, view)?;
                }
                let has_moved = if chooser.is_rolling() {
                    view.clock & SLOW == 0
                } else {
                    self.look.is_none_or(|look| look.who != chooser.look.who)
                };
                if has_moved && !chooser.has_chosen(CHARACTER) {
                    self.say(MOVES, is_behind, view)?;
                }
                self.go_to(&chooser, view)?;
                if let Kind::Cursor { count, .. } = self.kind {
                    row = u32::from(count >> 8);
                }
                self.is_seen = true;
            }
            State::Slows => {
                if chooser.has_done(CHARACTER) {
                    self.state = State::Leaves;
                }
                self.is_seen = !is_even;
            }
            State::Leaves => {
                if view.is_leaving {
                    self.state = State::Gone;
                }
                self.is_seen = true;
            }
            State::Gone => return Ok(()),
        }
        let index = if is_behind { TEXT + u32::from(!is_even) } else { self.side as u32 };
        self.piece.animation = Animation::row(view.program, TEXTS, index, row)?;
        Ok(())
    }

    fn go_to(&mut self, chooser: &Chooser, view: &View<'_>) -> Result<(), DataError> {
        self.look = Some(chooser.look);
        let [x, y] = chooser.at.map(u32::from);
        self.piece.x = i32::from(word(view.program, COLUMNS + 2 * x)?) * ONE;
        self.piece.y = i32::from(word(view.program, ROWS + 2 * y)?) * ONE;
        Ok(())
    }

    /// What a player does sounds where the cursor is.
    fn say(&self, sound: u16, is_quiet: bool, view: &mut View<'_>) -> Result<(), DataError> {
        const SIDE: u16 = 0x10;
        if !is_quiet {
            let sound = sound + SIDE * self.side as u16;
            view.says.push(at_column(view.program, sound, (self.piece.x >> 16) as i16)?);
        }
        Ok(())
    }

    /// A band (`0x86BAA`).
    fn step_band(&mut self, mut back: Option<Closes>, view: &View<'_>) -> Result<(), DataError> {
        const SPEED: i32 = 3 * ONE;
        const PATHS: [[Path; 2]; 2] = [
            [[0, 0xF8, -0x1E1, 0x1E], [0, 8, 0x1E1, -0x1E]],
            [[0xC0, 0x80, 0xC3C, -0xC3], [0xC0, 0x80, -0xC3C, 0xC3]],
        ];
        const HEIGHTS: [i16; 2] = [0xE8, 0x18];
        /// Where the one that comes from the middle goes, and what its speed gains.
        const OUT: [[i16; 2]; 2] = [[0xF8, 0x1E], [8, -0x1E]];
        const OPEN: i32 = 0x48 * ONE;
        let chooser = &view.choosers[self.side];
        let has_done = chooser.is_some_and(|one| one.has_done(CHARACTER));
        self.is_seen = true;
        match self.state {
            State::Starts => {
                let path = PATHS[usize::from(back.is_some())][self.side];
                let ([x, y], trip) = Trip::upright(path, HEIGHTS[self.side]);
                (self.trip, self.from) = (trip, y);
                [self.piece.x, self.piece.y] = [x, y].map(|at| i32::from(at) * ONE);
                self.speed = SPEED / if has_done { 2 } else { 1 };
                if self.side == 1 {
                    self.speed = -self.speed;
                }
                if back.is_some() {
                    self.piece.row = FRONT;
                } else {
                    self.piece.paint = Paint::Further(self.side as u8);
                }
                self.state = State::Comes;
                return self.show_band(back, view.program);
            }
            State::Comes => {
                if let Some(back) = &mut back {
                    back.step();
                }
                if self.trip.step(&mut self.piece) {
                    self.trip.end(&mut self.piece);
                    self.state = if has_done { State::Slows } else { State::Stays };
                    if back.is_some() {
                        self.round = OPEN;
                        self.piece.row = BEHIND;
                    }
                }
            }
            State::Stays | State::Slows if view.is_leaving => {
                self.state = State::Leaves;
                (self.trip.stops, self.trip.speed) = (self.from, 0);
                if back.is_some() {
                    [self.trip.stops, self.trip.more] = OUT[self.side];
                }
            }
            State::Stays => {
                if chooser.is_some_and(|one| one.has_chosen(CHARACTER)) {
                    self.state = State::Slows;
                    self.speed >>= 1;
                }
            }
            State::Slows => {}
            State::Leaves => {
                if self.trip.step(&mut self.piece) {
                    self.state = State::Gone;
                }
            }
            State::Again | State::Gone => {
                self.is_seen = false;
                return Ok(());
            }
        }
        if back.is_some() || !matches!(self.state, State::Comes | State::Gone) {
            let size = self.mark() as i16;
            turn_round(&mut self.round, self.speed, size);
        }
        self.show_band(back, view.program)
    }

    fn show_band(&mut self, back: Option<Closes>, program: &Memory) -> Result<(), DataError> {
        const MIDDLE: u32 = 8;
        self.kind = Kind::Band { back };
        let index = match back {
            // It is as it came again when it has gone, for a step.
            Some(_) if matches!(self.state, State::Comes | State::Gone) => {
                self.piece.animation = Animation::of(program, NAMES, MIDDLE as u8)?;
                return Ok(());
            }
            _ => band_index(back, self.side),
        };
        self.piece.x = i32::from((self.round >> 16) as i16 % ROW) * ONE;
        let row = (self.round >> 16) as u32 / ROW as u32;
        self.piece.animation = Animation::row(program, NAMES, index, row)?;
        Ok(())
    }

    /// What has three phases (`0x85F0C`, `0x86336`, `0x867DE` and `0x86DF8`).
    fn step_phase(&mut self, view: &mut View<'_>) -> Result<(), DataError> {
        self.is_seen = false;
        let Some(chooser) = view.choosers[self.side] else { return Ok(()) };
        if self.phase == EVERYTHING {
            return Ok(());
        }
        match self.state {
            State::Starts if chooser.has_done(self.phase) => {
                self.phase += 1;
                return Ok(());
            }
            State::Starts | State::Again => {
                let is_new = self.state == State::Starts;
                self.state = State::Comes;
                return self.start(is_new, &chooser, view);
            }
            State::Comes => {
                if self.trip.step(&mut self.piece) {
                    self.trip.end(&mut self.piece);
                    self.state = State::Stays;
                }
            }
            State::Stays => {
                if chooser.has_chosen(self.phase) {
                    self.state = State::Leaves;
                    (self.trip.stops, self.trip.speed) = (self.from, 0);
                    if self.kind == Kind::Label && self.phase != CHARACTER {
                        self.say(CHOSEN, false, view)?;
                    }
                }
            }
            State::Leaves => {
                if self.trip.step(&mut self.piece) {
                    self.state = State::Gone;
                }
            }
            State::Slows | State::Gone => {
                if chooser.has_done(self.phase) {
                    self.phase += 1;
                    self.state = State::Starts;
                    self.marks = Default::default();
                }
                return Ok(());
            }
        }
        (self.is_seen, self.was_seen) = (true, true);
        self.go_on(&chooser, view)
    }

    /// Where it comes from in each phase, and what it is.
    fn start(
        &mut self,
        is_new: bool,
        chooser: &Chooser,
        view: &mut View<'_>,
    ) -> Result<(), DataError> {
        const NAME: [Path; 2] = [[-0x60, 0x60, 0x1697, -0x169], [0x1E0, 0x120, -0x1696, 0x169]];
        const STRIP: [Path; 2] = [[-8, 0x18, 0x3C3, -0x3C], [0x188, 0x168, -0x3C3, 0x3C]];
        const WIDE: [Path; 2] = [[-8, 0x28, 0x5A5, -0x5A], [0x188, 0x158, -0x5A5, 0x5A]];
        const SPEEDS: [Path; 2] = [[-0x28, 0x3C, 0xBC3, -0xBC], [0x1A8, 0x144, -0xBC3, 0xBC]];
        const BODY: [Path; 2] = [[-0x50, 0x30, 0xF0F, -0xF1], [0x1D0, 0x150, -0xF0F, 0xF1]];
        const STYLES: [Path; 2] = [[-0x48, 0x38, 0xF0F, -0xF0], [0x1C8, 0x148, -0xF0F, 0xF0]];
        const PORTRAIT: [Path; 2] = [[-0x48, 0x38, 0xF0F, -0xF1], [0x1C8, 0x148, -0xF0F, 0xF1]];
        const POINTER: [Path; 2] = [[-0x28, 0x58, 0xF0F, -0xF0], [0x1A8, 0x128, -0xF0F, 0xF0]];
        const ARROW: [Path; 2] = [[-0x30, 0x10, 0x787, -0x78], [0x1B0, 0x170, -0x787, 0x78]];
        /// The label goes up and down: where it starts, where it stops, and its speed.
        const LABEL: [Path; 2] = [[0xF4, 0xDC, -0x555, 0xAA], [0xC, 0x24, 0x555, -0xAA]];
        const LABEL_SPEED: i32 = 3 * ONE / 2;
        const FAST: i32 = -2 * ONE;
        const SLOW: i32 = -ONE;
        const COLORS: [u8; 2] = [6, 0];
        let side = self.side;
        let program = view.program;
        let who = u32::from(chooser.look.who);
        let own = Paint::Own;
        let further = |more: usize| Paint::Further(more as u8);
        if self.kind == Kind::Label && self.phase == CHARACTER {
            let [from, stops, speed, more] = LABEL[side];
            if is_new {
                (self.piece.x, self.piece.y) = (0, 0);
                self.speed = if side == 0 { LABEL_SPEED } else { -LABEL_SPEED };
            }
            // It keeps the fraction that it had.
            self.piece.y = (i32::from(from) * ONE) | (self.piece.y & 0xFFFF);
            (self.trip, self.from) = (Trip { is_across: false, speed, more, stops }, from);
            self.look = Some(chooser.look);
            self.piece.animation = Animation::row(program, NAMES, LABELS + 2 * side as u32, who)?;
            return Ok(());
        }
        let text = |index: usize| Animation::of(program, TEXTS, index as u8);
        let strip = |index: usize, row| Animation::row(program, NAMES, index as u32, row);
        let height = self.piece.y >> 16;
        let (path, y, part, paint, animation) = match (self.kind, self.phase) {
            (Kind::Name { index }, CHARACTER) => {
                let paint = if index == 0 { further(side) } else { own };
                (NAME[side], 0x31, PORTRAITS, paint, strip(3, 0)?)
            }
            (Kind::Name { index: 0 }, STYLE) => (STRIP[side], 0, PORTRAITS, own, strip(0x12, 0)?),
            (Kind::Name { .. }, STYLE) => {
                (WIDE[side], 0, PORTRAITS, own, strip(0xE + 2 * side, who)?)
            }
            (Kind::Name { index }, _) => {
                let index = usize::from(index);
                (SPEEDS[side], [0x98, 0x68][index], COMMON, own, text(0x11 + index)?)
            }
            (Kind::Body, CHARACTER) => {
                (BODY[side], 0x20, 0, further(8 + side), Animation::default())
            }
            (Kind::Body, STYLE) => (STYLES[side], height as i16, COMMON, own, text(8 + side)?),
            (Kind::Body, _) => (STRIP[side], 0, PORTRAITS, own, strip(0x13, 0)?),
            (Kind::Portrait, CHARACTER) => {
                (PORTRAIT[side], 0x88, PORTRAITS, further(4 * side), Animation::default())
            }
            (Kind::Portrait, STYLE) => (STYLES[side], 0x80, COMMON, own, text(5 + 2 * side)?),
            (Kind::Portrait, _) => (WIDE[side], 0, PORTRAITS, own, strip(0xE + 2 * side, who)?),
            (_, STYLE) => (POINTER[side], 0, COMMON, own, Animation::default()),
            _ => (ARROW[side], 0, COMMON, further(side), text(0x18 + side)?),
        };
        let ([x, y], trip) = Trip::across(path, y);
        (self.trip, self.from) = (trip, x);
        [self.piece.x, self.piece.y] = [x, y].map(|at| i32::from(at) * ONE);
        (self.piece.part, self.piece.paint, self.piece.animation) = (part, paint, animation);
        let is_whole = matches!(self.kind, Kind::Body | Kind::Portrait);
        self.piece.looks_right = is_whole && self.phase == CHARACTER && side == 0;
        self.speed = match path {
            _ if path == STRIP[side] => FAST,
            _ if path == WIDE[side] => SLOW,
            _ => 0,
        };
        self.look = None;
        self.colors = COLORS;
        match (self.kind, self.phase) {
            (Kind::Label, STYLE) => self.point_at(chooser.look, program)?,
            (Kind::Label, _) => self.piece.y = speed_height(view.speed),
            _ => {}
        }
        Ok(())
    }

    /// What it does while it is seen.
    fn go_on(&mut self, chooser: &Chooser, view: &mut View<'_>) -> Result<(), DataError> {
        let program = view.program;
        let look = chooser.look;
        let who = u32::from(look.who);
        let has_other = |last: Option<Look>| last.is_none_or(|last| last.who != look.who);
        let has_changed =
            has_other(self.look) || self.look.is_none_or(|last| last.style != look.style);
        let size = self.mark() as i16;
        let paints = &mut view.paints[self.side];
        if self.speed != 0 && self.kind != Kind::Label {
            turn_round(&mut self.piece.y, self.speed, size);
        }
        match (self.kind, self.phase) {
            (Kind::Label, CHARACTER) => {
                if has_other(self.look) {
                    if chooser.random == 0 {
                        self.state = State::Again;
                    } else {
                        self.look = Some(look);
                        let index = LABELS + 2 * self.side as u32;
                        self.piece.animation = Animation::row(program, NAMES, index, who)?;
                    }
                }
                let size = self.mark() as i16;
                turn_round(&mut self.piece.x, self.speed, size);
            }
            (Kind::Label, STYLE) => {
                if has_changed {
                    self.say(MOVES, false, view)?;
                    self.point_at(look, program)?;
                }
            }
            (Kind::Label, _) => {
                self.colors[0] -= 1;
                if self.colors[0] == 0 {
                    self.colors = [NEXT_COLOR, (self.colors[1] + 1) & 3];
                    paints.cursor = Some(cursor_colors(0, self.colors[1]));
                }
                let height = speed_height(view.speed);
                if height != self.piece.y {
                    self.say(MOVES, false, view)?;
                    self.piece.y = height;
                }
            }
            (Kind::Name { index }, CHARACTER) => {
                if index == 1 {
                    self.piece.looks_right = view.clock & 1 != 0;
                } else if has_other(self.look) {
                    self.look = Some(look);
                    self.piece.animation = Animation::row(program, NAMES, 2, who)?;
                }
            }
            (Kind::Name { index }, SPEED) => {
                let is_this = view.speed == index;
                self.piece.paint = Paint::Further(u8::from(!is_this));
                self.is_nudged = is_this;
                self.piece.animation.step(program)?;
            }
            (Kind::Body, CHARACTER) => {
                const POSE: u8 = 0x2A;
                // Its colors come a step later.
                paints.body = self.look.or(paints.body);
                if has_changed {
                    self.body = Some(Body::new(program, look.contender().character, POSE)?);
                } else if let Some(body) = &mut self.body {
                    body.step(program)?;
                }
                self.look = Some(look);
            }
            (Kind::Body, STYLE) => {
                self.colors[0] -= 1;
                let last = self.look.map_or(0, |last| last.style);
                let is_next = self.colors[0] == 0;
                if is_next {
                    self.colors = [NEXT_COLOR, (self.colors[1] + 1) & 3];
                }
                if is_next || self.look.is_some() {
                    paints.cursor = Some(cursor_colors(last, self.colors[1]));
                }
                self.piece.y = style_height(look.style);
                self.look = Some(look);
            }
            (Kind::Portrait, CHARACTER) => {
                paints.portrait = self.look.or(paints.portrait);
                if has_changed {
                    let index = (3 + 2 * i32::from(look.style)) as u32;
                    self.piece.animation = Animation::row(program, LISTS, index, who)?;
                }
                self.look = Some(look);
            }
            (Kind::Portrait, STYLE) => {
                self.piece.animation.step(program)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// At one of the styles.
    fn point_at(&mut self, look: Look, program: &Memory) -> Result<(), DataError> {
        const POINTERS: u32 = 0xD;
        self.look = Some(look);
        self.piece.y = style_height(look.style);
        let row = (look.style + 1) as u32;
        self.piece.animation =
            Animation::row(program, TEXTS, POINTERS + 2 * self.side as u32, row)?;
        Ok(())
    }

    /// What goes with the pointer of the styles, and with the speeds (`0xB2768`).
    fn step_marks(&mut self, view: &View<'_>) -> Result<(), DataError> {
        const TREMBLES: u8 = 0x10;
        const STYLES: u32 = 0x30;
        const NAMED: u8 = 0x10;
        let mark = self.mark();
        let is_first = self.state == State::Comes && !self.is_seen;
        match (self.kind, self.phase) {
            (Kind::Label, STYLE) if self.state != State::Starts => {
                for (at, one) in self.marks.iter_mut().enumerate() {
                    if !self.was_seen || mark == 0 {
                        one.number = 0;
                        continue;
                    }
                    if one.number != mark {
                        let [list, row] = mark.to_be_bytes();
                        let place = (u32::from(row) + STYLES) / Animation::FRAME;
                        one.animation = match at {
                            0 => Animation::row(view.program, TEXTS, list.into(), place)?,
                            _ => Animation::of(view.program, TEXTS, NAMED)?,
                        };
                        // The first one does not tremble.
                        one.trembles = if is_first { 0 } else { TREMBLES };
                        one.number = mark;
                    }
                    one.shake = one.trembles;
                    one.trembles = one.trembles.saturating_sub(1);
                }
            }
            (Kind::Name { index }, SPEED) if self.state != State::Starts => {
                let one = &mut self.marks[0];
                if one.animation == Animation::default() {
                    one.animation = Animation::of(view.program, TEXTS, mark as u8)?;
                } else if view.speed == index {
                    one.animation.step(view.program)?;
                }
                one.number = if self.was_seen { mark } else { 0 };
            }
            _ => {}
        }
        Ok(())
    }

    /// The objects that draw it, with what goes behind it and in front of it.
    fn list(
        &self,
        program: &Memory,
        choosers: &[Option<Chooser>; 2],
        columns: i16,
    ) -> Result<Vec<Object>, DataError> {
        const NUDGE: i32 = 4 * ONE;
        let ahead = if self.side == 0 { 1 } else { -1 };
        let is_apart =
            matches!(self.kind, Kind::Label | Kind::Name { .. } | Kind::Body | Kind::Portrait);
        let mut piece = self.piece.away(if is_apart { columns } else { 0 }, self.side == 1);
        if self.is_nudged {
            piece.x += ahead * NUDGE;
        }
        match (self.kind, self.phase) {
            (Kind::Board { is_behind, turn }, _) => {
                let blocks = if is_behind {
                    holes(program, choosers, turn.shows_players)?
                } else {
                    Sprite::read(program, piece.animation.content(program)?)?.blocks
                };
                turned(program, &piece, blocks, [turn.size; 2], turn.angle)
            }
            (Kind::Band { back: Some(back) }, _)
                if matches!(self.state, State::Comes | State::Gone) =>
            {
                let blocks = Sprite::read(program, piece.animation.content(program)?)?.blocks;
                turned(program, &piece, blocks, [0, back.size], 0)
            }
            (Kind::Band { back }, _) if columns != 0 => {
                // Each of its pictures is the same text some tiles farther on.
                let count = (self.mark() as i16 / ROW).max(1);
                let row = (self.round >> 16) as i16 / ROW;
                let index = band_index(back, self.side);
                let mut objects = piece.list(program)?;
                for is_right in [false, true] {
                    let away = if is_right { -columns } else { columns } / ROW;
                    let row = (row + away).rem_euclid(count);
                    let animation = Animation::row(program, NAMES, index, row as u32)?;
                    let more = Piece { animation, ..piece.away(columns, is_right) };
                    objects.extend(more.list(program)?);
                }
                Ok(objects)
            }
            (Kind::Body, CHARACTER) => match &self.body {
                Some(body) => body.list(program, &piece, false),
                None => Ok(Vec::new()),
            },
            (Kind::Label, STYLE) => {
                const FAR: i32 = 0x30 * ONE;
                let mut objects = Vec::new();
                for (at, one) in
                    self.marks.iter().enumerate().rev().filter(|(_, one)| one.number != 0)
                {
                    let shake = i32::from(one.shake);
                    let shake = if shake & 1 == 0 { shake } else { -shake } >> 1;
                    let mut mark = Piece { animation: one.animation, ..piece.clone() };
                    if at == 1 {
                        mark.paint = Paint::Further(self.side as u8);
                    }
                    mark.x -= ahead * FAR;
                    mark.y += shake * ONE;
                    objects.extend(mark.list(program)?);
                }
                objects.extend(piece.list(program)?);
                Ok(objects)
            }
            (Kind::Name { .. }, SPEED) => {
                const BELOW: i32 = 0x18 * ONE;
                let mut objects = piece.list(program)?;
                let one = &self.marks[0];
                if one.number != 0 {
                    piece.animation = one.animation;
                    piece.y -= BELOW;
                    piece.looks_right = self.side == 0;
                    objects.extend(piece.list(program)?);
                }
                Ok(objects)
            }
            _ => piece.list(program),
        }
    }
}

/// Which one of the lists has the pictures of a band that goes on and on.
fn band_index(back: Option<Closes>, side: usize) -> u32 {
    const BANDS: [u32; 2] = [4, 6];
    const OPEN: u32 = 7;
    if back.is_some() { OPEN } else { BANDS[side] }
}

/// What is behind each face (`0x85CE0`).
fn holes(
    program: &Memory,
    choosers: &[Option<Chooser>; 2],
    shows_players: bool,
) -> Result<Vec<Block>, DataError> {
    const PLACES: u32 = 0x8_AC56;
    const FACES: usize = 25;
    const CORNERS: usize = 4;
    const HOLE: [u16; 2] = [0x25CC, 0x1116];
    const CORNER: [u16; 2] = [0x560, 0x1100];
    let mut all = [HOLE; FACES + CORNERS];
    all[FACES..].fill(CORNER);
    if shows_players {
        const WHERE: u32 = Memory::encrypted(0x8_5D52);
        const NOWHERE: u8 = 0x80;
        const PICTURES: u32 = 0x8_80A4 + 0xA;
        for chooser in choosers.iter().flatten() {
            let place = byte(program, WHERE + u32::from(chooser.look.who))?;
            if place & NOWHERE != 0 {
                continue;
            }
            if chooser.random == 0 {
                all[usize::from(place)][0] = CORNER[0];
            } else {
                let from = PICTURES + 4 * u32::from(place);
                all[FACES + usize::from(chooser.random & 3)] =
                    [word(program, from)?, word(program, from + 2)?];
            }
        }
    }
    let block = |(at, [code, attributes]): (u32, [u16; 2])| {
        let place = PLACES + 4 * at;
        Ok(Block {
            x: word(program, place)? as i16,
            y: word(program, place + 2)? as i16,
            code: code.wrapping_add(ADDED_TILES),
            attributes,
        })
    };
    (0..).zip(all).map(block).collect()
}

/// Puts some blocks with another size, in each direction, and turned (`0x2145A`). Those that are far are left out of the screen.
fn turned(
    program: &Memory,
    piece: &Piece,
    blocks: Vec<Block>,
    size: [i16; 2],
    angle: u16,
) -> Result<Vec<Object>, DataError> {
    const TURNS: u32 = 0x2_1C90;
    const POSITION: u16 = 0x3FF;
    const ACROSS: core::ops::RangeInclusive<i16> = -0x240..=0x1C0;
    const UPRIGHT: core::ops::RangeInclusive<i16> = -0x310..=0xF0;
    let (x, y) = piece.place();
    let [across, upright] = size.map(|one| i32::from(one >> 8));
    let grow = |at: i32, half: i32, size: i32| {
        let more = (at + half) * size;
        (at + i32::from(more as i16 >> 4)) as i16 as i32
    };
    let turn = TURNS + 8 * u32::from(angle >> 8);
    let mut by = [0; 4];
    for (at, one) in (turn..).step_by(2).zip(&mut by) {
        *one = i32::from(word(program, at)? as i16);
    }
    let put = |block: Block| {
        let [low, high] = [(block.attributes >> 8) & 0xF, block.attributes >> 12];
        let half = [low, high].map(|tiles| 8 * i32::from(tiles) + 8);
        let mut at =
            [grow(block.x.into(), half[0], across), grow(block.y.into(), half[1], upright)];
        if angle >> 8 != 0 {
            let [a, b] = [at[0] + half[0], at[1] + half[1]];
            at = [
                ((a * by[0]) >> 8) + ((b * by[1]) >> 8) - half[0],
                ((a * by[2]) >> 8) + ((b * by[3]) >> 8) - half[1],
            ];
        }
        let [across, upright] = [at[0] as i16 + x, at[1] as i16 + y];
        let across = if ACROSS.contains(&across) { across } else { *ACROSS.end() };
        let upright = if UPRIGHT.contains(&upright) { upright } else { *UPRIGHT.end() };
        Object {
            x: across as u16 & POSITION | piece.priority,
            y: upright as u16 & POSITION | ADDED_PART,
            code: block.code,
            attributes: piece.paint.apply(block.attributes),
        }
    };
    Ok(blocks.into_iter().map(put).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_closes_and_stays_closed() {
        let mut band = Closes::default();
        band.step();
        assert_eq!(band, Closes { size: -0x200, speed: -0x1DE });
        for _ in 0..0x20 {
            band.step();
        }
        assert_eq!(band.size, -0x1000);
    }

    #[test]
    fn the_board_turns_to_the_only_one() {
        assert_eq!(turns([true, false]), -1);
        assert_eq!(turns([false, true]), 1);
        assert_eq!(turns([true; 2]), 0);
    }

    #[test]
    fn who_was_there_only_chooses_the_speed() {
        let character = Character { index: 5, style: Style::X, is_bare: false };
        let has = Contender { character, has_kick_colors: true, hides_style: false };
        let screen =
            Choose::new([Some(Enters::Has(has)), Some(Enters::Chooses(3))], 0, 0, false, true);
        assert_eq!(screen.chosen()[0], Some(has));
        let done = screen.choosers.map(|one| one.map(|one| one.has_done(STYLE)));
        assert_eq!(done, [Some(true), Some(false)]);
    }
}
